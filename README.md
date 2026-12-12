# V E S P E R

**[English README](README.en.md)** · [YouTube で見る](https://youtu.be/LLG2__LdU-0) · [Windows 版をダウンロード](https://github.com/Yasei-no-otoko/vesper-dxr/releases/latest)

海上天文台の天球儀を巡る、56秒のリアルタイム映像作品です。夕日の差す回廊を抜けて海面まで下降し、32秒で日食を迎えます。幾何形状、波、空、光、カメラ、ステレオ音源はすべてプログラムで生成します。

[参考映像](https://x.com/ChatGPT/status/2131516978896703535) の海辺の建築、鉄骨のリズム、低い視点の水面反射から着想を得ました。映像・音声・3Dモデルの流用はありません。

## 再生

Windows x64 で ZIP を展開し、`VESPER.exe` を実行します。同梱の `D3D12` フォルダーは実行ファイルの隣に置いてください。ネット接続、Rust、追加のアセットは不要です。

- 既定ではメイン画面に全画面表示し、56秒で終了します。途中で閉じるには **Esc** を押します。
- 32秒付近に強い光と低音が入ります。初回は音量を控えめにしてください。消音は `--mute` です。
- 初回はシェーダーのドライバー処理、加速構造の構築、音声合成のあとで再生を開始します。

| 実行例 | 動作 |
|---|---|
| `.\VESPER.exe --display 2` | Windows の DISPLAY2 に表示 |
| `.\VESPER.exe --windowed` | 1920 × 1080 のウィンドウで再生 |
| `.\VESPER.exe --width 2560 --height 1440 --mute` | 描画解像度を下げて消音再生 |
| `.\VESPER.exe --sdr` | SDR の 8 ビット出力に固定 |
| `.\VESPER.exe --hdr` | scRGB の FP16 出力を要求 |
| `.\VESPER.exe --probe` | アダプターと Direct3D 12 の機能を表示 |
| `.\VESPER.exe --still eclipse.png --time 36` | 36秒時点を 4K SDR PNG で保存 |
| `.\VESPER.exe --bench 600 --hdr` | 全編を等間隔に600フレーム抽出して非表示で測定 |
| `.\VESPER.exe --validate-display` | 非表示のスワップチェーンで8時点の表示用ピクセルを検査 |
| `.\VESPER.exe --rehearse` | 非表示で56秒間、60 fpsを上限に実時間再生し、無音のサンプルで音声デバイスを確認 |

全画面では画面の物理解像度に合わせます。描画バッファーの幅はコピー時の行境界に合わせて64ピクセル単位に丸めます。明示指定できる幅は64～7680で64の倍数、高さは36～4320です。幅だけを指定すると16:9になります。

## HDR

起動時に対象画面の `IDXGIOutput6::GetDesc1` と DXGI の色空間サポートを調べます。Windows で HDR を有効にした画面にはフリップモデルの `R16G16B16A16_FLOAT` を使い、リニア scRGB で出力します。SDR 画面には別のトーンマッピングを適用します。

HDR を見るには Windows の「設定」→「システム」→「ディスプレイ」で対象画面の「HDR を使用する」をオンにしてから起動します。アプリは Windows の設定を変更しません。`--hdr` は出力形式を指定します。デスクトップが SDR のときは Windows の合成・表示段階でハイライトが制限されることがあります。

[Microsoft の HDR ガイド](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/high-dynamic-range) に沿って scRGB の 1.0 を 80 cd/m² としています。拡散白は最大160 cd/m²です。ハイライトの上限はモニターの公称ピークを最大2000 cd/m²まで使用します。値を取得できない場合や250未満の場合は800 cd/m²を仮定します。ヘッドレスの HDR ベンチマークと YouTube 用マスターは1000 cd/m²設定です。PNG と `--export` のプレビューは SDR です。

## 描画と音響

- Rust から Windows の Direct3D 12 と DXGI を直接呼び出します。[Agility SDK 1.621.0](https://devblogs.microsoft.com/directx/directx12agility/) と DXC 1.10.2611.19 を固定し、この GPU に合わせた Shader Model 6.8 の DXIL を実行ファイルに埋め込みます。機能の照会は [ID3D12Device16::CheckFeatureSupport1](https://microsoft.github.io/DirectX-Specs/d3d/D3D12CheckFeatureSupportWithSDKVersion.html) に SDK バージョン621を渡します。
- 起動時に回廊、天球儀、海食崖を三角形に展開し、BLAS と TLAS を構築します。主光線、遮蔽、反射、散乱の遮光判定は DXR 1.1 のインライン RayQuery を使います。動く惑星や軌道、海面は解析的に交差を計算します。
- 5つのコンピュートパスで主画像、低解像度の光芒、時間方向の再投影、ブルーム、最終出力を処理します。カットを跨ぐ履歴は破棄します。各パスの同期には Enhanced Barriers、ブルームにはネイティブ16ビット演算を使います。Shader Model 6.8 の WaveSize 範囲指定で32または64レーンを許容し、32を優先します。
- 水面には分散関係の異なる10成分の波を重ね、日食の瞬間に同心円状の波を発生させます。反射には二次光線を使います。天空と泡、濡れた石、緑青、光冠は手続き型の表現です。
- 音響は44.1 kHz、16ビット、ステレオです。Rust で合成し WinMM に渡します。音声デバイスが使えない場合も無音で再生できます。
- 対象は feature level 12_2、DXR 1.1、SM 6.8、Native16、Enhanced Barriers 対応の Windows x64 環境です。CPU レンダラーや他 API への自動切り替えはありません。

## ソースからビルド

x64 MSVC 版の Rust、Visual Studio の C++ ビルドツールと Windows SDK、PowerShell を用意します。次をリポジトリ直下で実行してください。

```powershell
.\tools\setup.ps1
cargo test --locked --release
cargo run --locked --release -- --windowed
.\tools\package.ps1
```

セットアップは NuGet から固定バージョンの SDK と DXC を `work` に取得し、SHA-256 を検証します。ビルド時に必要なランタイムを実行ファイルの隣にコピーします。`--debug` を使う場合は同じバージョンの `d3d12SDKLayers.dll` を `target/release/D3D12` にコピーしてください。

### YouTube 用 4K HDR マスター

10 ビット版 libx265 と AAC が使える FFmpeg を用意します。中間ファイルは約83.6 GBです。

```powershell
.\target\release\vesper.exe --youtube work/master --fps 60
.\tools\youtube.ps1 -FFmpeg ffmpeg
python tools/verify_master.py outputs/VESPER-4K60-HDR.mp4
```

3840 × 2160 で全3360フレームを直接レンダリングします。最終パスで 1000 cd/m² をピークとするリニア scRGB を BT.2020 原色に変換し、ST 2084 の PQ 信号に符号化します。2 × 2 ピクセル単位で色差を平均した 10 ビットの Y′CbCr 4:2:0（リミテッドレンジ）を GPU から読み戻します。

`tools/light_levels.rs` は全フレームの色差を2 × 2のブロックごとに復元し、各画素の最大RGB成分にPQの逆変換を適用します。量子化による上限超過を1000 cd/m²に収めたうえで、全画素の最大値と各フレームの平均値の最大を求め、切り上げた値を MaxCLL と MaxFALL に使います。

FFmpeg は HEVC Main 10 と 48 kHz ステレオ AAC を MP4 に格納します。[YouTube の HDR 動画の要件](https://support.google.com/youtube/answer/7126552?hl=ja) に合わせて PQ、BT.2020、マスタリングディスプレイの情報を指定し、[推奨ビットレート](https://support.google.com/youtube/answer/1722171?hl=ja) をもとに映像の目標を78 Mbpsとしています。最後の検証スクリプトは PyAV と NumPy で全フレームと音声を復号します。

### SDR プレビューの生成

Python と PyAV を使用します。下記の 1080p60 設定では、一時ファイルに約28 GBの領域が必要です。

```powershell
.\target\release\vesper.exe --export work/render --width 1920 --height 1080 --fps 60
python tools/preview.py work/render outputs/VESPER.mp4 --width 1920 --height 1080 --fps 60
```

`--export` は固定時刻でシーンを再描画し `frames.rgba` と `score.wav` に保存します。通常の再生ではこれらのファイルを使用しません。

## 測定の読み方

`--bench` は起動処理後に4フレームの準備描画を行います。GPU 時間はタイムスタンプクエリで5パスを囲んだ値です。wall fps は同期を含む処理速度で、画面へのコピー、垂直同期、音声、ファイル書き出しは含みません。通常の再生は Present(1) を使います。

検証記録はソースに含まれる `VALIDATION.md`、サードパーティーのライセンスは `NOTICE.txt` および配布版の `D3D12/LICENSE.txt` を参照してください。
