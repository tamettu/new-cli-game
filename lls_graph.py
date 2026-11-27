import matplotlib.pyplot as plt

# 讀取 log.txt（0=綠點植物, 1=藍點草食, 2=粉紅肉食, 3=紅點頂級）
data = {0: [], 1: [], 2: [], 3: []}

with open("log.txt", "r") as f:
    for line in f:
        parts = line.strip().split("|")
        for p in parts:
            if p.strip():
                sid, count = map(int, p.split())
                data[sid].append(count)

ticks = [i * 70 for i in range(len(data[0]))]

fig, (ax1, ax2, ax3) = plt.subplots(3, 1, figsize=(12, 8), sharex=True)

ax1.plot(ticks, data[0], color="green", label="0: Plants (Green)")
ax1.set_ylabel("Plants")
ax1.legend(loc="upper right")
ax1.grid(True, alpha=0.3)

ax2.plot(ticks, data[1], color="deepskyblue", label="1: Herbivores (Blue)")
ax2.set_ylabel("Blue")
ax2.legend(loc="upper right")
ax2.grid(True, alpha=0.3)

ax3.plot(ticks, data[2], color="hotpink", label="2: Carnivores (Pink)")
ax3.plot(ticks, data[3], color="red", label="3: Top Predator (Red)")
ax3.set_ylabel("Predators")
ax3.set_xlabel("Loop Ticks")
ax3.legend(loc="upper right")
ax3.grid(True, alpha=0.3)

plt.tight_layout()
plt.savefig("eco_graph.png", dpi=150) # 存成圖片
plt.show() # 直接跳出視窗互動縮放！

