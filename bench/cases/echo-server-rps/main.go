// net/http on both ends with keep-alives off, so each request opens its
// own connection as in main.ts; c goroutines keep c requests in flight,
// and the runtime spreads the server's and clients' goroutines over
// every core, where main.ts runs on one thread
package main

import (
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
)

func main() {
	n, _ := strconv.Atoi(os.Args[1])
	inFlight, _ := strconv.Atoi(os.Args[2])
	prefix := os.Args[3]

	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		panic(err)
	}
	srv := &http.Server{Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, err := io.ReadAll(r.Body)
		if err != nil {
			panic(err)
		}
		w.Header().Set("Content-Type", "text/plain")
		w.Header().Set("Content-Length", strconv.Itoa(len(body)))
		w.Write(body)
	})}
	srv.SetKeepAlivesEnabled(false)
	go srv.Serve(ln)

	url := "http://" + ln.Addr().String() + "/echo"
	client := &http.Client{Transport: &http.Transport{DisableKeepAlives: true}}
	var next, matched, total int64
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
				body := prefix + strconv.FormatInt(i, 10)
				req, err := http.NewRequest("POST", url, strings.NewReader(body))
				if err != nil {
					panic(err)
				}
				req.Header.Set("Content-Type", "text/plain")
				res, err := client.Do(req)
				if err != nil {
					panic(err)
				}
				text, err := io.ReadAll(res.Body)
				res.Body.Close()
				if err != nil {
					panic(err)
				}
				if res.StatusCode == 200 && string(text) == body {
					atomic.AddInt64(&matched, 1)
				}
				atomic.AddInt64(&total, int64(len(text)))
			}
		}()
	}
	wg.Wait()
	srv.Close()
	fmt.Println(matched, total)
}
