#!/bin/sh
# sf-benchmark.sh — sample Song Finder resource use + system power over time.
# Runs ON the phone. Appends one line per interval to ~/sf-benchmark.log.
# Usage: sf-benchmark.sh [DURATION_SECS] [INTERVAL_SECS]
DURATION="${1:-720}"
INTERVAL="${2:-10}"
OUT="$HOME/sf-benchmark.log"
BAT=$(upower -e 2>/dev/null | grep -i bat | head -1)

# Instantaneous CPU% of a pid over a short window, via /proc/<pid>/stat jiffies.
# Strip everything up to the LAST ") " (the comm field is parenthesised and may
# contain spaces); the remaining fields are state ppid ... utime(12) stime(13).
cpu_window() {
    p="$1"; win="$2"
    [ -r "/proc/$p/stat" ] || { echo "NA"; return; }
    hz=$(getconf CLK_TCK 2>/dev/null || echo 100)
    a=$(sed 's/.*) //' "/proc/$p/stat" 2>/dev/null | awk '{print $12, $13}')
    sleep "$win"
    [ -r "/proc/$p/stat" ] || { echo "NA"; return; }
    b=$(sed 's/.*) //' "/proc/$p/stat" 2>/dev/null | awk '{print $12, $13}')
    awk -v hz="$hz" -v win="$win" -v a="$a" -v b="$b" 'BEGIN {
        split(a, x, " "); split(b, y, " ")
        d = (y[1]-x[1]) + (y[2]-x[2])
        printf "%.1f", d*100.0/(hz*win)
    }'
}

echo "# sf-benchmark start $(date -u +%FT%TZ) duration=${DURATION}s interval=${INTERVAL}s bat=$BAT" > "$OUT"
end=$(( $(date +%s) + DURATION ))
while [ "$(date +%s)" -lt "$end" ]; do
    pid=$(pgrep -x song-finder | head -1)
    ts=$(date -u +%FT%TZ)
    if [ -n "$pid" ]; then
        cpu=$(cpu_window "$pid" 2)
        rss=$(awk '/VmRSS/{print $2}' "/proc/$pid/status" 2>/dev/null)
        threads=$(awk '/Threads/{print $2}' "/proc/$pid/status" 2>/dev/null)
    else
        cpu=NA; rss=NA; threads=NA
    fi
    up=$(upower -i "$BAT" 2>/dev/null)
    rate=$(echo "$up" | awk '/energy-rate/{print $2}')
    pct=$(echo "$up" | awk '/percentage/{print $2}')
    volt=$(echo "$up" | awk '/voltage:/{print $2}')
    echo "$ts pid=$pid cpu_pct=$cpu rss_kb=$rss threads=$threads power_w=$rate batt_pct=$pct volt_v=$volt" >> "$OUT"
    sl=$(( INTERVAL - 3 )); [ "$sl" -lt 1 ] && sl=1
    sleep "$sl"
done
echo "# sf-benchmark end $(date -u +%FT%TZ)" >> "$OUT"