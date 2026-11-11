package main

import (
	"container/heap"
	"fmt"
	"os"
	"strconv"
	"time"
)

// each timer records its heap slot so a clear removes it from the middle
type timer struct {
	when, seq uint64
	f         func(int64)
	arg       int64
	slot      int
}

type timerHeap []*timer

func (h timerHeap) Len() int { return len(h) }
func (h timerHeap) Less(i, j int) bool {
	return h[i].when < h[j].when || (h[i].when == h[j].when && h[i].seq < h[j].seq)
}
func (h timerHeap) Swap(i, j int) {
	h[i], h[j] = h[j], h[i]
	h[i].slot = i
	h[j].slot = j
}
func (h *timerHeap) Push(x any) {
	t := x.(*timer)
	t.slot = len(*h)
	*h = append(*h, t)
}
func (h *timerHeap) Pop() any {
	old := *h
	t := old[len(old)-1]
	old[len(old)-1] = nil
	*h = old[:len(old)-1]
	return t
}

var start = time.Now()
var timers timerHeap
var nextSeq uint64

func nowMs() uint64 {
	return uint64(time.Since(start).Milliseconds())
}

func setTimeout(f func(int64), delay uint64, arg int64) *timer {
	t := &timer{when: nowMs() + delay, seq: nextSeq, f: f, arg: arg}
	nextSeq++
	heap.Push(&timers, t)
	return t
}

func clearTimeout(t *timer) {
	heap.Remove(&timers, t.slot)
}

// the loop: run the earliest timer once due, sleeping until it is
func runTimers() {
	for len(timers) > 0 {
		now := nowMs()
		if timers[0].when > now {
			time.Sleep(time.Duration(timers[0].when-now) * time.Millisecond)
			continue
		}
		t := heap.Pop(&timers).(*timer)
		t.f(t.arg)
	}
}

var n, total, fired int64

func fire(i int64) {
	total = total + i
	fired = fired + 1
	if fired == n/2 {
		fmt.Println(total)
	}
}

func main() {
	n, _ = strconv.ParseInt(os.Args[1], 10, 64)
	handles := make([]*timer, 0)
	for i := int64(0); i < n; i = i + 1 {
		handles = append(handles, setTimeout(fire, 1+uint64(i%4), i))
	}
	for i := int64(0); i < n; i = i + 2 {
		clearTimeout(handles[i])
	}
	runTimers()
}
