// net/http on both ends with keep-alives off, so each request opens its
// own connection as in main.ts; c goroutines keep c requests in flight,
// and the runtime spreads the server's and clients' goroutines over
// every core, where main.ts runs on one thread. encoding/json marshals
// and unmarshals a struct with the record's fields, where JSON.parse
// builds a general object
package main

import (
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"strconv"
	"sync"
	"sync/atomic"
	"unicode/utf16"
)

type Record struct {
	ID     int64    `json:"id"`
	Name   string   `json:"name"`
	Score  int64    `json:"score"`
	Tags   []string `json:"tags"`
	Active bool     `json:"active"`
}

func main() {
	n, _ := strconv.Atoi(os.Args[1])
	inFlight, _ := strconv.Atoi(os.Args[2])
	label := os.Args[3]

	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		panic(err)
	}
	srv := &http.Server{Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		id, err := strconv.ParseInt(r.URL.Path[6:], 10, 64)
		if err != nil {
			panic(err)
		}
		rec := Record{ID: id, Name: label + "-" + strconv.FormatInt(id, 10), Score: id * 3, Tags: []string{"a", "b"}, Active: id&1 == 0}
		body, err := json.Marshal(&rec)
		if err != nil {
			panic(err)
		}
		w.Header().Set("Content-Type", "application/json")
		w.Header().Set("Content-Length", strconv.Itoa(len(body)))
		w.Write(body)
	})}
	srv.SetKeepAlivesEnabled(false)
	go srv.Serve(ln)

	base := "http://" + ln.Addr().String() + "/item/"
	client := &http.Client{Transport: &http.Transport{DisableKeepAlives: true}}
	var next, scores, names int64
	var wg sync.WaitGroup
	for k := 0; k < inFlight && k < n; k++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for {
				i := atomic.AddInt64(&next, 1) - 1
				if i >= int64(n) {
					return
				}
				res, err := client.Get(base + strconv.FormatInt(i, 10))
				if err != nil {
					panic(err)
				}
				text, err := io.ReadAll(res.Body)
				res.Body.Close()
				if err != nil {
					panic(err)
				}
				var rec Record
				if err := json.Unmarshal(text, &rec); err != nil {
					panic(err)
				}
				atomic.AddInt64(&scores, rec.Score)
				atomic.AddInt64(&names, int64(len(utf16.Encode([]rune(rec.Name)))))
			}
		}()
	}
	wg.Wait()
	srv.Close()
	fmt.Println(scores, names)
}
