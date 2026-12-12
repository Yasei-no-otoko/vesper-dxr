#!/usr/bin/env python3
"""Encode VESPER's raw frame stream and score.wav into an H.264 MP4 preview."""

from __future__ import annotations

import argparse
import math
import sys
import wave
from fractions import Fraction
from pathlib import Path
from typing import Iterator


def _arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input_dir", type=Path, help="directory containing frames.rgba and score.wav")
    parser.add_argument("output", type=Path, help="destination .mp4 file")
    parser.add_argument("--width", type=int, required=True, help="raw frame width in pixels")
    parser.add_argument("--height", type=int, required=True, help="raw frame height in pixels")
    parser.add_argument("--fps", type=int, required=True, help="frame rate")
    parser.add_argument("--seconds", type=float, default=56, help="clip duration (default: 56; useful for short test inputs)")
    parser.add_argument("--crf", type=int, default=16, help="H.264 constant quality, 0-51 (default: 16)")
    return parser.parse_args()


def _validate(args: argparse.Namespace) -> tuple[Path, Path, int, int]:
    if args.width <= 0 or args.height <= 0 or args.fps <= 0:
        raise ValueError("width, height, and fps must be positive")
    if not math.isfinite(args.seconds) or args.seconds <= 0:
        raise ValueError("seconds must be a positive finite number")
    if not 0 <= args.crf <= 51:
        raise ValueError("crf must be between 0 and 51")
    frame_count_float = args.seconds * args.fps
    sample_count_float = args.seconds * 44100
    if not frame_count_float.is_integer() or not sample_count_float.is_integer():
        raise ValueError("seconds must produce an integral number of frames and 44.1 kHz audio samples")
    frame_count, sample_count = int(frame_count_float), int(sample_count_float)

    frame_path = args.input_dir / "frames.rgba"
    audio_path = args.input_dir / "score.wav"
    if not frame_path.is_file():
        raise FileNotFoundError(f"missing raw frame stream: {frame_path}")
    if not audio_path.is_file():
        raise FileNotFoundError(f"missing audio: {audio_path}")
    expected_frame_bytes = args.width * args.height * 4 * frame_count
    actual_frame_bytes = frame_path.stat().st_size
    if actual_frame_bytes != expected_frame_bytes:
        raise ValueError(f"frames.rgba is {actual_frame_bytes} bytes; expected {expected_frame_bytes} for {frame_count} frames")
    with wave.open(str(audio_path), "rb") as wav:
        if wav.getnchannels() != 2 or wav.getsampwidth() != 2 or wav.getframerate() != 44100:
            raise ValueError("score.wav must be stereo PCM16 at 44100 Hz")
        actual_samples = wav.getnframes()
    if actual_samples != sample_count:
        raise ValueError(f"score.wav has {actual_samples} samples per channel; expected {sample_count}")
    return frame_path, audio_path, frame_count, sample_count


def _set_bt709(stream: object) -> None:
    # FFmpeg's AVColor* enum values: BT.709 primaries/trc/matrix, limited range.
    context = stream.codec_context
    context.color_primaries = 1
    context.color_trc = 1
    context.colorspace = 1
    context.color_range = 1


def _video_packets(container: object, stream: object, frame_path: Path, width: int,
                   height: int, fps: int, frame_count: int) -> Iterator[object]:
    import av

    frame_size = width * height * 4
    frame_time_base = Fraction(1, fps)
    with frame_path.open("rb") as raw:
        for index in range(frame_count):
            rgba = raw.read(frame_size)
            if len(rgba) != frame_size:
                raise ValueError(f"unexpected end of frames.rgba at frame {index}")
            frame = av.VideoFrame(width, height, format="rgba")
            plane = frame.planes[0]
            row_bytes = width * 4
            if plane.line_size == row_bytes:
                plane.update(rgba)
            else:
                padded = bytearray(plane.buffer_size)
                for row in range(height):
                    start = row * row_bytes
                    padded[row * plane.line_size:row * plane.line_size + row_bytes] = rgba[start:start + row_bytes]
                plane.update(padded)
            frame.pts = index
            frame.time_base = frame_time_base
            for packet in stream.encode(frame):
                yield packet
    yield from stream.encode(None)


def _audio_packets(container: object, stream: object, audio_path: Path) -> Iterator[object]:
    import av

    resampler = av.AudioResampler(format="fltp", layout="stereo", rate=44100)
    sample_pts = 0
    with av.open(str(audio_path), mode="r") as source:
        audio = source.streams.audio[0]
        for packet in source.demux(audio):
            for decoded in packet.decode():
                for frame in resampler.resample(decoded):
                    frame.pts = sample_pts
                    frame.time_base = Fraction(1, 44100)
                    sample_pts += frame.samples
                    for encoded in stream.encode(frame):
                        yield encoded
        for frame in resampler.resample(None):
            frame.pts = sample_pts
            frame.time_base = Fraction(1, 44100)
            sample_pts += frame.samples
            for encoded in stream.encode(frame):
                yield encoded
    yield from stream.encode(None)


def _packet_time(packet: object) -> Fraction:
    pts = packet.dts if packet.dts is not None else packet.pts
    return Fraction(pts or 0) * packet.time_base


def _mux_sorted(container: object, video_packets: Iterator[object], audio_packets: Iterator[object]) -> None:
    """Keep PyAV's interleaved muxer fed in DTS order for bounded buffering."""
    import heapq

    heap: list[tuple[Fraction, int, object, Iterator[object]]] = []
    for index, iterator in enumerate((video_packets, audio_packets)):
        try:
            packet = next(iterator)
        except StopIteration:
            continue
        heapq.heappush(heap, (_packet_time(packet), index, packet, iterator))
    while heap:
        _, index, packet, iterator = heapq.heappop(heap)
        container.mux(packet)
        try:
            following = next(iterator)
        except StopIteration:
            continue
        heapq.heappush(heap, (_packet_time(following), index, following, iterator))


def main() -> int:
    args = _arguments()
    output_path = args.output
    try:
        frame_path, audio_path, frame_count, _ = _validate(args)
        try:
            import av
        except ImportError as exc:
            raise RuntimeError("PyAV is required; install it in the active Python environment") from exc

        output_path.parent.mkdir(parents=True, exist_ok=True)
        with av.open(str(output_path), mode="w", format="mp4", options={"movflags": "+faststart"}) as output:
            video = output.add_stream("libx264", rate=args.fps, options={
                "crf": str(args.crf), "preset": "fast", "pix_fmt": "yuv420p",
            })
            video.width = args.width
            video.height = args.height
            video.pix_fmt = "yuv420p"
            video.codec_context.time_base = Fraction(1, args.fps)
            _set_bt709(video)

            audio = output.add_stream("aac", rate=44100)
            audio.layout = "stereo"
            audio.bit_rate = 256_000
            audio.codec_context.time_base = Fraction(1, 44100)
            _mux_sorted(output,
                        _video_packets(output, video, frame_path, args.width, args.height, args.fps, frame_count),
                        _audio_packets(output, audio, audio_path))
        print(f"Wrote {output_path} ({args.seconds:g}s, {args.width}x{args.height} @ {args.fps} fps)")
        return 0
    except (OSError, ValueError, RuntimeError) as exc:
        print(f"preview: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
