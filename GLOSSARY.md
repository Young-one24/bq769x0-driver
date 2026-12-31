# BQ769x0 Driver

TI BQ76920 / BQ76930 / BQ76940 电池模拟前端的通用 Rust 驱动。手册规定的行为归驱动，产品决定的行为归调用方。

## Language

**AFE**:
BQ769x0 芯片本身：测量电芯、电流和温度，执行硬件保护，驱动充放电 FET。它需要 **Host** 配合，不是完整的 BMS。
_Avoid_: BMS、电池管理芯片

**Driver**:
本 crate。负责手册规定的内容：寄存器访问、测量值换算、保护阈值编码、模式切换序列。
_Avoid_: 库、管理器

**Host**:
使用 **Driver** 的一方。负责产品决定的内容：采样节拍、重试与失联恢复、何时清除 **Fault Flag**、何时开关 FET。
_Avoid_: 应用、上层

**Fault Flag**:
**AFE** 锁存的一个故障标志，只能由 **Host** 明确要求清除。标志被清除不代表故障条件已消失。
_Avoid_: 错误、告警、状态位

**Part Number**:
**AFE** 的完整料号，例如 BQ7694003。它同时决定型号、I2C 地址和是否带 CRC。
_Avoid_: 型号（型号只指 BQ76920 / BQ76930 / BQ76940）

**Cell**:
电池包里一节真实存在的电芯，从最低电位起按 1..=N 编号。
_Avoid_: 通道、VCn

**Cell Input**:
**AFE** 的一个电芯测量通道（VCn 与 VCn-1 之间）。串数没用满时，部分 **Cell Input** 被短接，不对应任何 **Cell**。
_Avoid_: 电芯、cell

**Requested Threshold**:
**Host** 希望保护触发的电压或电流。**AFE** 只有离散档位，通常无法精确达到。

**Effective Threshold**:
**AFE** 实际采用的保护阈值。它绝不会比 **Requested Threshold** 更晚触发。
_Avoid_: 设定值、最近档位

**Cold Start**:
**AFE** 自启动以来还没被 **Driver** 配置过。此时的 **Fault Flag** 可能只是启动干扰。
_Avoid_: 上电、首次启动

**Warm Start**:
**Host** 重启，而 **AFE** 一直在运行并保留着之前的配置。此时的 **Fault Flag** 是真实的故障记录。
_Avoid_: 热重启、恢复
