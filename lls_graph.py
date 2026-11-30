import re
import matplotlib.pyplot as plt
from matplotlib.animation import FuncAnimation

# 解析格式："<trophic_level> <total>" 或 "<trophic_level> <total>(<sub>)"
ITEM_PATTERN = re.compile(r"^(\d+)\s+(\d+)(?:\((\d+)\))?$")

# 改回原本經典固定配色（若出現 4 級以上則依序使用備用色）
FIXED_COLORS = {
    0: "green",
    1: "deepskyblue",
    2: "hotpink",
    3: "red",
}
EXTRA_COLORS = ["orange", "purple", "brown", "olive", "cyan", "navy"]

def get_level_color(lvl: int) -> str:
    if lvl in FIXED_COLORS:
        return FIXED_COLORS[lvl]
    return EXTRA_COLORS[(lvl - 4) % len(EXTRA_COLORS)]

# 建立上下兩張共用 X 軸的子圖
fig, (ax_total, ax_diff) = plt.subplots(2, 1, figsize=(13, 8), sharex=True)

def update(frame):
    history_total = {}
    history_diff = {}
    tick_count = 0

    try:
        with open("log.txt", "r") as f:
            lines = f.readlines()

        for i, line in enumerate(lines):
            # 跳過 Rust 正在寫入、還沒換行的最後半行資料
            if i == len(lines) - 1 and not line.endswith("\n"):
                continue

            parts = [p.strip() for p in line.strip().split("|") if p.strip()]
            if not parts:
                continue

            tick_total = {}
            tick_diff = {}

            for p in parts:
                match = ITEM_PATTERN.match(p)
                if not match:
                    continue
                lvl = int(match.group(1))
                total_val = int(match.group(2))
                sub_val = int(match.group(3)) if match.group(3) is not None else 0

                tick_total[lvl] = tick_total.get(lvl, 0) + total_val
                tick_diff[lvl] = tick_diff.get(lvl, 0) + (total_val - sub_val)

            if not tick_total:
                continue

            all_levels = set(history_total.keys()) | set(tick_total.keys())
            for lvl in all_levels:
                if lvl not in history_total:
                    history_total[lvl] = [0] * tick_count
                    history_diff[lvl] = [0] * tick_count
                history_total[lvl].append(tick_total.get(lvl, 0))
                history_diff[lvl].append(tick_diff.get(lvl, 0))


            tick_count += 1

    except (FileNotFoundError, ValueError):
        return

    if tick_count == 0:
        return

    ticks = [i * 70 for i in range(tick_count)]

    for ax in (ax_total, ax_diff):
        ax.clear()
        ax.grid(True, alpha=0.3)

    for lvl in sorted(history_total.keys()):
        color = get_level_color(lvl)
        curr_total = history_total[lvl][-1]
        curr_diff = history_diff[lvl][-1]

        # 上圖：完整數量 n
        ax_total.plot(
            ticks,
            history_total[lvl],
            color=color,
            linewidth=1.6,
            label=f"Level {lvl}: {curr_total}",
        )

        # 下圖：扣除括號後的數量 n - (n)
        ax_diff.plot(
            ticks,
            history_diff[lvl],
            color=color,
            linewidth=1.6,
            label=f"Level {lvl}: {curr_diff}",
        )

    ax_total.set_ylabel("Total Amount (n)")
    ax_total.set_title("Trophic Levels Population (Total vs. Net without Sub-count)")

    ax_diff.set_ylabel("Net Amount: n - (n)")
    ax_diff.set_xlabel("Loop Ticks")

    # 圖例固定放在圖表右上方外側，絕不遮擋折線
    ax_total.legend(
        loc="upper left",
        bbox_to_anchor=(1.01, 1.0),
        borderaxespad=0.0,
        title="Total (n)",
    )
    ax_diff.legend(
        loc="upper left",
        bbox_to_anchor=(1.01, 1.0),
        borderaxespad=0.0,
        title="Net: n - (n)",
    )

    plt.tight_layout()

ani = FuncAnimation(fig, update, interval=2000, cache_frame_data=False)
plt.show()

