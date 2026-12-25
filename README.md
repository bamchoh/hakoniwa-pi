# はこにわ

小さな島で、性格の違う 4 匹の動物がのんびり暮らすのを眺めるアプリ。Raspberry Pi 4 の画面いっぱいに動く。

![春の島。畑、花だん、ベンチ、小道のあかりがそろっている](docs/images/spring.png)

- もち (くま)、そら (うさぎ)、つむぎ (ねこ)、なみ (ペンギン) が、散歩、昼寝、釣り、虫とり、畑、楽器、ブランコ、おしゃべりをして過ごす。
- 眺めるだけ。お世話の義務も、点数も、急かす通知もない。
- 島の時刻は現実と同じ。朝昼夜で明るさが変わり、夜はみんな家で寝る。場所を教えると、天気もそこの本当の天気になり、あしたの予報も出る。
- 季節で木や草の色が変わり、お花見、夏まつり、ハロウィン、クリスマスなど 11 の行事がある。
- 島は日ごとに育つ。野菜は 4〜8 日で実り、花だんやさんばしは、みんなで何日もかけて作る。
- ときどき、クジラやイルカ、渡り鳥が来る。
- 音楽と効果音は、すべてプログラムが計算して作る。時刻、行事、お客さんごとに曲が変わる。右上のボタンで消せる。
- ひとこと、会話、寝る前の日記は、Pi の中の小さな言語モデルが書く。Claude API のキーを入れると Claude が書き、ネットが切れたときだけ Pi の中のモデルに戻る。
- 動物をクリックすると、今の気分、仲の良さ、日記が見られる。Esc で終わる。

| | |
|---|---|
| ![雪の降るクリスマスの夜](docs/images/christmas.png) | ![海でしおをふくクジラ](docs/images/whale.png) |

## 使い方

PC には Podman だけが要る。ビルドはコンテナの中で行う。

```sh
scripts/dev.sh cargo test
scripts/dev.sh cargo build && scripts/preview.sh hakoniwa --time 14.5   # 窓を開かずに画面を画像にする
scripts/dev.sh cargo run --example sheet target/sheet.png               # 住人のしぐさの一覧

scripts/fetch-model.sh                                                  # 言語モデル (約 890MB) を取得
scripts/dev.sh cargo build --release --target aarch64-unknown-linux-gnu
scripts/deploy.sh pi@raspberrypi
```

Pi で (画面を使っているものは先に止める):

```sh
cd ~/hakoniwa
./pi-run.sh 600 -- --llm ~/hakoniwa/llm --data ~/hakoniwa/data          # 10 分動かして、fps などをまとめる
```

### 電源を入れたら映るようにする

`scripts/deploy.sh` で送った後、Pi で行う。ほかの表示 (gpui-kiosk、raden-kiosk) があれば、その自動起動だけを無効にする。

```sh
sudo raspi-config nonint disable_overlayfs && sudo reboot   # 書き込み保護があるときだけ。この後にもう一度 deploy.sh で送る
cd ~/hakoniwa && sudo ./install-kiosk.sh                    # 更新も同じ。元に戻すのは --uninstall
sudo raspi-config nonint enable_overlayfs && sudo reboot    # 保護を戻す
```

起動中と終了中の文字の代わりに絵を出すには、保護を戻す前に `sudo ./install-splash.sh` も実行する。起動の設定 (`/boot/firmware/cmdline.txt` と `config.txt`) を書きかえ、元の姿を同じ場所の `*.before-splash` に残す。元に戻すのは `--uninstall`。起動しなくなったら、SD カードを PC に挿し、2 つのファイルを控えの中身に戻す。

Claude に話させるときは、[Claude Console](https://platform.claude.com/keys/api-keys) で作ったキーを SD カードに残らない所へ送り、導入のときに渡す。2 回目からは要らない。

```sh
ssh pi@raspberrypi 'umask 077; cat > /dev/shm/claude.key' < ~/.config/hakoniwa/claude.key           # PC で
sudo CLAUDE_KEY=/dev/shm/claude.key ./install-kiosk.sh; rm /dev/shm/claude.key                       # Pi で
```

場所も同じように `sudo PLACE=FILE ./install-kiosk.sh` で渡す。

思い出は `/var/lib/hakoniwa/data` に残る。保護があるときは、`HAKONIWA` という名前の ext4 の USB メモリを挿すと、自動でそこに残る。USB メモリの準備 (中身はすべて消える):

```sh
lsblk -o NAME,SIZE,TRAN,MODEL    # USB メモリの名前を必ず確かめる
sudo mkfs.ext4 -L HAKONIWA -E root_owner=$(id -u hakoniwa):$(id -g hakoniwa) /dev/sdX1
```

左の「今日のできごと」には、だれが何をしたかが新しい順に出る。

右上の新聞のボタンか `n` キーで、一番新しいニュースの番組を流す。もう一度押すと止まる。

右上のスピーカーのボタンか `m` キーで音を消せる。次に始めたときも、そのまま。

| 引数 | 意味 |
|---|---|
| `--llm DIR` | `llama-server` と `.gguf` のあるフォルダ。なければ、用意した文で話す |
| `--claude FILE` | Claude API のキーを書いたファイル。なければネットにはつながない |
| `--place FILE` | 「緯度 経度」を書いたファイル。15 分ごとに、その場所の本当の天気と気温に合わせ、あしたの予報も左上に出す。なければ島だけの天気 |
| `--news URL` | ニュースの RSS のアドレス。15 分ごとに読み、本物のニュースの見出しを画面の下に流す。なければ流さない |
| `--podcast URL` | ニュースのポッドキャスト。`--sound` があるとき、6 時から 21 時まで、新しい回が出たら 1 時間に 1 度まで流す。6 分より長い回は、ボタンを押したときだけ流す |
| `--sound DEVICE` | 音を出す先 (ALSA の名前)。`auto` なら、つながっている HDMI の画面。なければ音もボタンもない |
| `--visit birds\|whale\|dolphins` | いつもそのお客さんを呼ぶ (見本用) |
| `--data DIR` | 記憶 (`memory.json`) を残すフォルダ。先に作っておく。なければ、終わると忘れる |
| `--time 14.5` | 始まりの時刻 |
| `--date 2026-10-31` | 始まりの日付。季節と行事の見た目を確かめるときに使う |
| `--weather sunny\|cloudy\|rain\|snow` | 天気を固定する |
| `--seed N` | 島の過ごし方を固定する |
| `--snapshot FILE` | 1 枚描いて終わる |

### SD カードのイメージを作る

公式の Raspberry Pi OS Lite にはこにわを載せた、書き込むだけのイメージを PC で作る。root は要らない。先に上の手順でビルドし、モデルとフォントを `target/` にそろえておく。

```bash
scripts/build-image.sh --ssh-key ~/.ssh/id_ed25519.pub
# → target/image/hakoniwa.img.xz
```

1. Raspberry Pi Imager の「カスタムイメージ」で SD カードに書き込む。**OS の設定 (利用者名や Wi-Fi) は使わない。** 使うと初回設定が上書きされて始まらない。
2. Claude に話させるなら、SD カードを PC に挿したまま、見えている領域 (`bootfs`) に、キーを書いた `claude.key` を置く。本当の天気に合わせるなら、「緯度 経度」を書いた `place` も置く。Pi が受け取ると、元のファイルは消える。
3. Pi に挿し、画面をつないで電源を入れる。置かなかった物は、最初に画面 (英語) で聞かれる。3 分以内に Enter を押すと、キーボードから入れられる。何もしなければ、なしで進む。
4. あとは Pi が自分で導入し、再起動すると島が映る。導入にネットワークは要らない (あれば、キーが正しいかをその場で確かめる)。途中で電源が切れても、入れ直せばやり直す。

以後の SD カードは書き込み保護になる。うまくいかないときは、`bootfs` の `hakoniwa/firstboot.log` を見る。キーボードは日本語の配列にしてある (`--keyboard us` などで変えられる)。

イメージにキーと場所は入らない。思い出も入らない (USB メモリの側にある)。ほかの選び方は `--help`。

## しくみ

- 動きは、眠気、空腹、さみしさ、退屈の 4 つの値と性格から決まる。言語モデルを待って止まることはない (`src/world.rs`)。
- 言語モデルは別のプロセスで動き、画面より低い優先度で 2 コアだけ使う。頼むのは 60 秒以上あけ、75℃ 以上では休む (`src/llm.rs`)。
- 出てくる文字を日本語だけに制限し、変な文は捨てて、用意した文を使う (`src/talk.rs`)。
- Claude は、ひとりごとと会話を Haiku 5.5、日記と会話の一部 (5 回に 1 回、1 日 20 回まで) を Opus 5.6 で書く。会話は、2 匹分をまとめて 1 本の台本として頼む (`src/chat.rs`)。頼むのは 1 日 1000 回まで。失敗したら 5 分休み、その間は Pi の中のモデルを使う (`src/claude.rs`, `src/voice.rs`)。送るのは性格、時刻、天気、できごと、最近のせりふだけ。
- 画面は変わった所だけを描き直し、30fps に抑える (`src/scene.rs`)。

## 使っているもの

- 言語モデル: [sarashina2.2-1b-instruct-v0.1](https://huggingface.co/sbintuitions/sarashina2.2-1b-instruct-v0.1) (MIT)。圧縮版は [mradermacher](https://huggingface.co/mradermacher/sarashina2.2-1b-instruct-v0.1-GGUF) のもの
- 実行: [llama.cpp](https://github.com/ggml-org/llama.cpp) b13691 (MIT)
- 天気: [Open-Meteo](https://open-meteo.com/) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)、非商用は無料)。場所は約 10km の細かさに丸めて送る
- ニュース: 自動起動の設定では [NHK](https://news.web.nhk/newsweb/) の主要ニュースの RSS。見出しと配信元の名前だけを出す。見出しは配信元のもので、このリポジトリには含めない。別の RSS に変えるときは `deploy/hakoniwa-kiosk.service` の `--news` を書きかえ、その RSS の利用条件に従う
- ニュースの番組: 自動起動の設定では [NHK ラジオニュースのポッドキャスト](https://www.nhk.or.jp/radionews/)。番組は手を加えずにそのまま流し、保存も再配信もしない。このリポジトリには含めない。MP3 の読み取りは [Symphonia](https://github.com/pdeljanov/Symphonia) (MPL-2.0)
- 描画: [raden](https://github.com/shiguredo/raden)。文字: BIZ UDPゴシック (OFL)

どちらも `scripts/fetch-model.sh` が取得し、このリポジトリには含めない。

## Pi 4 での実測

2026-12-25、1920×1080、10 分、昼の島、言語モデルあり:

| 項目 | 結果 |
|---|---|
| 滑らかさ | 平均 29.9fps、最低 26.7fps (上限 30) |
| 1 コマの描画 | 約 1.6 ミリ秒 |
| CPU (1 コア = 100%) | アプリ 6%、cage 5%。言語モデルは考えている間だけ 2 コア |
| メモリ | アプリ 54MB、言語モデル 約 1.3GB |
| 最高温度 | 78.4℃ |
| 画面のハング | 0 |

この間に頼んだ 7 文のうち 6 文がそのまま使えた。PC で 36 文を作らせた試験では 23 文が使えた (ひとこと 11/12、会話 7/12、日記 5/12)。残りは用意した文に置き換わる。同じ場面で Claude は 33 文が使えた (11/12、11/12、11/12)。使った量から計算した料金は月 $2〜3 (2026-12 の価格)。会話を台本にした今の版は、会話だけで月 $8 ほどの見込み (1 日 100 回として)。

これは最初の版の値。行事や音を足した今の版は、雨のクリスマスにクジラが来る場面 (45 秒、言語モデルなし、音あり) で平均 29.8fps、最低 26.7fps、75.0℃。

## ライセンス

[MIT](LICENSE)。使っているものは、それぞれのライセンスに従う。
