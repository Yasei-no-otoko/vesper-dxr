"""Audit the decoded YouTube master. Requires PyAV and NumPy."""
from fractions import Fraction
from pathlib import Path
import argparse
import av
import numpy as np


def validate(path):
    with av.open(str(path)) as media:
        video = media.streams.video[0]
        sound = media.streams.audio[0]
        print(f"{path.name}  {path.stat().st_size:,} bytes")
        print(video, video.average_rate, video.time_base, video.duration)
        print(sound, sound.time_base, sound.duration)
        assert (video.width, video.height) == (3840, 2160)
        assert video.codec_context.name == "hevc"
        assert video.codec_context.profile == "Main 10"
        assert video.average_rate == 60
        assert video.duration * video.time_base == 56
        assert sound.codec_context.name == "aac"
        assert sound.codec_context.sample_rate == 48000
        assert sound.codec_context.channels == 2
        assert abs(float(sound.duration * sound.time_base) - 56) < 0.03
        video.thread_type = "AUTO"
        count = 0
        mastering = False
        content_light = False
        for frame in media.decode(video=0):
            assert frame.pts * frame.time_base == Fraction(count, 60), count
            assert frame.format.name == "yuv420p10le"
            if count % 480 == 0 or count in (96, 1930, 2160, 3359):
                c = video.codec_context
                tags = (c.color_primaries, c.color_trc, c.colorspace, c.color_range)
                assert tuple(map(int, tags)) == (9, 16, 9, 1), tags
                metadata = [s.type.name for s in frame.side_data]
                mastering |= "MASTERING_DISPLAY_METADATA" in metadata
                content_light |= "CONTENT_LIGHT_LEVEL" in metadata
                y = frame.planes[0]
                samples = np.frombuffer(y, np.dtype("<u2")).reshape(-1, y.line_size // 2)
                samples = samples[:2160, :3840]
                print(f"frame {count:4}: Y' {samples.min()}..{samples.max()}, "
                      f"mean {samples.mean():.1f}; HDR tags {tags}; {metadata}")
                if count in (0, 3359):
                    assert samples.max() < 80
                else:
                    assert samples.max() > 440
            count += 1
        assert count == 3360, count
        assert mastering, "Missing mastering-display SEI"
        assert content_light, "Missing content-light SEI"
    with av.open(str(path)) as media:
        n, peak, squares = 0, 0., 0.
        for frame in media.decode(audio=0):
            values = frame.to_ndarray().astype(np.float64)
            peak = max(peak, float(np.abs(values).max()))
            squares += float((values ** 2).sum())
            n += frame.samples
        assert abs(n - 56 * 48000) <= 1024, n
        assert .02 < peak < 1.05, peak
        print(f"{count} complete video frames. Audio {n} samples/channel including AAC padding, "
              f"peak {peak:.4f}, RMS {(squares/(n*2))**.5:.4f}")
    print("HDR master verified.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("file", type=Path)
    validate(parser.parse_args().file)
