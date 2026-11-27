import matplotlib.pyplot as plt
from matplotlib.animation import FuncAnimation

fig, (ax1, ax2, ax3) = plt.subplots(3, 1, figsize=(12, 8), sharex=True)

def update(frame):
    data = {0: [], 1: [], 2: [], 3: []}
    try:
        with open("log.txt", "r") as f:
            for line in f:
                parts = [p.strip() for p in line.strip().split("|") if p.strip()]
                if len(parts) < 4:
                    continue # 跳過還沒寫完的半行資料
                for p in parts:
                    sid, count = map(int, p.split())
                    data[sid].append(count)
    except (FileNotFoundError, ValueError):
        return

    if not data[0]:
        return

    ticks = [i * 70 for i in range(len(data[0]))]

    for ax in (ax1, ax2, ax3):
        ax.clear()
        ax.grid(True, alpha=0.3)

    ax1.plot(ticks, data[0], color="green", label=f"0: Plants ({data[0][-1]})")
    ax1.set_ylabel("Plants")
    ax1.legend(loc="upper right")

    ax2.plot(ticks, data[1], color="deepskyblue", label=f"1: Blue ({data[1][-1]})")
    ax2.set_ylabel("Blue")
    ax2.legend(loc="upper right")

    ax3.plot(ticks, data[2], color="hotpink", label=f"2: Pink ({data[2][-1]})")
    ax3.plot(ticks, data[3], color="red", label=f"3: Red ({data[3][-1]})")
    ax3.set_ylabel("Predators")
    ax3.set_xlabel("Loop Ticks")
    ax3.legend(loc="upper right")

    plt.tight_layout()

ani = FuncAnimation(fig, update, interval=2000, cache_frame_data=False)
plt.show()

