# claudelight

屏幕右下角的常驻状态灯。当 Claude Code（或其他工具）跑完一个任务时，亮灯提醒你。

```
红灯 = 出错了
绿灯 = 成功完成
黄闪 = 在等你确认某个操作
全灭 = 空闲
```

点击灯可以关掉它。下次有新状态时自动重新亮起。

---

## 目录

1. [启动与停止](#1-启动与停止)
2. [自动开机启动](#2-自动开机启动)
3. [调整外观大小](#3-调整外观大小)
4. [调整颜色](#4-调整颜色)
5. [从其他工具发送状态](#5-从其他工具发送状态)
6. [修改后如何重新编译](#6-修改后如何重新编译)
7. [项目文件说明](#7-项目文件说明)

---

## 1. 启动与停止

**启动：**
```bash
/Users/washing/Desktop/notifier/target/release/claudelight &
```

**停止：**
```bash
/Users/washing/Desktop/notifier/target/release/claudelight --stop
```

**检查是否在运行：**
```bash
pgrep claudelight
```

> Claude Code 的钩子（hooks）已经配置好了。只要 claudelight 在运行，Claude Code 跑完任务后就会自动触发亮灯。

---

## 2. 自动开机启动

已通过 macOS LaunchAgent 配置好，登录时自动启动。

**如果想手动重新加载：**
```bash
launchctl unload ~/Library/LaunchAgents/com.claudelight.plist
launchctl load   ~/Library/LaunchAgents/com.claudelight.plist
```

**如果想彻底禁用开机启动：**
```bash
launchctl unload ~/Library/LaunchAgents/com.claudelight.plist
```

---

## 3. 调整外观大小

打开文件 `src/render.rs`，修改顶部的这几个数字：

```rust
pub const WIN_W: u32 = 60;    // 窗口宽度（像素）
pub const WIN_H: u32 = 172;   // 窗口高度（像素）

const CORNER_R: f32  = 13.0;  // 圆角大小
const LIGHT_D: f32   = 36.0;  // 每个灯的直径
const LIGHT_GAP: f32 = 9.0;   // 灯与灯之间的间距
```

**WIN_H 的计算公式：**
```
WIN_H = LIGHT_D × 3 + LIGHT_GAP × 2 + 边距（约 40）
```

**预设尺寸参考：**

| 尺寸 | WIN_W | WIN_H | CORNER_R | LIGHT_D | LIGHT_GAP |
|------|-------|-------|----------|---------|-----------|
| 小   | 30    | 86    | 7.0      | 18.0    | 4.5       |
| 中（默认） | 60 | 172 | 13.0   | 36.0    | 9.0       |
| 大   | 90    | 258   | 19.0     | 54.0    | 13.5      |

修改完成后，按照 [第 6 节](#6-修改后如何重新编译) 重新编译。

---

## 4. 调整颜色

同样在 `src/render.rs`，找到调色板部分：

```rust
fn bg()      -> Color { c(28, 28, 30)       }   // 背景色（深灰）
fn border()  -> Color { c(58, 58, 60)       }   // 边框色
fn dim()     -> Color { c(44, 44, 46)       }   // 灯熄灭时的颜色
fn red()     -> Color { c(255, 55, 95)      }   // 红灯颜色
fn yellow()  -> Color { c(255, 214, 10)     }   // 黄灯颜色
fn green()   -> Color { c(52, 199, 89)      }   // 绿灯颜色
```

`c(R, G, B)` 中填入 0–255 的 RGB 值即可。可以用任意取色器获取颜色代码。

---

## 5. 从其他工具发送状态

claudelight 监听本机 TCP 端口 **62957**，接受 JSON 消息。任何工具都可以发送：

**格式：**
```json
{"source": "工具名称", "status": "状态"}
```

**状态值：**
| status    | 效果     |
|-----------|----------|
| `running` | 黄灯（实心）|
| `waiting` | 黄灯（闪烁）|
| `success` | 绿灯     |
| `error`   | 红灯     |
| `idle`    | 清除该来源 |

**用 Python 发送（推荐）：**
```python
import socket
s = socket.create_connection(('127.0.0.1', 62957))
s.sendall(b'{"source":"hermes","status":"error","msg":"连接断开"}\n')
s.close()
```

**用 Shell 脚本发送：**
```bash
bash /Users/washing/Desktop/notifier/scripts/notify.sh '{"source":"hermes","status":"running"}'
```

**多个来源同时活跃时**，显示优先级最高的状态：
```
红 > 黄闪 > 黄 > 绿
```
例如：hermes 报错（红）+ Claude 成功（绿）→ 显示红灯。

---

## 6. 修改后如何重新编译

所有的界面、颜色、大小修改完成后，需要重新编译才能生效。步骤：

**第一步：编译**
```bash
~/.cargo/bin/cargo build --release
```
> 首次编译需要下载依赖，约 1–2 分钟。之后修改只需几秒。
> 编译成功的标志：最后一行显示 `Finished`，没有 `error`。

**第二步：重启进程**
```bash
/Users/washing/Desktop/notifier/target/release/claudelight --stop
/Users/washing/Desktop/notifier/target/release/claudelight &
```

完成。

---

## 7. 项目文件说明

```
notifier/
├── src/
│   ├── main.rs          # 主程序：窗口、事件循环、点击/拖拽逻辑
│   ├── render.rs        # 绘图：灯的大小、颜色、布局 ← 改外观在这里
│   ├── state.rs         # 状态机：管理多个来源的状态、优先级
│   ├── server.rs        # TCP 服务器：监听端口 62957
│   └── platform/
│       └── macos.rs     # macOS 专属：悬浮窗口、不抢焦点
│
├── scripts/
│   └── notify.sh        # Shell 客户端脚本（Claude Code 钩子调用的）
│
├── install.py           # 安装/卸载 Claude Code 钩子和开机启动
├── Cargo.toml           # Rust 项目依赖声明（不需要手动改）
└── README.md            # 本文档
```

---

## 操作参考卡

| 操作 | 命令 |
|------|------|
| 启动 | `…/claudelight &` |
| 停止 | `…/claudelight --stop` |
| 重新编译 | `~/.cargo/bin/cargo build --release` |
| 查看日志 | `cat /tmp/claudelight.log` |
| 重启开机项 | `launchctl unload/load ~/Library/LaunchAgents/com.claudelight.plist` |
| 拖动位置 | 左键拖动窗口 |
| 关灯 | 左键单击窗口 |
| 退出程序 | 右键单击窗口 |
