// The source of a Go crypto/tls server that speaks only TLS 1.2, for recording the
// captures of tests/data/capture_tls12_go_*.rs: it takes one connection,
// answers one HTTP request and closes.
//
//	go run tls12_server.go <address file> <cert.pem> <key.pem> <suite, hex> <curve id>
package main

import (
	"bufio"
	"crypto/tls"
	"fmt"
	"os"
	"strconv"
)

func main() {
	cert, err := tls.LoadX509KeyPair(os.Args[2], os.Args[3])
	if err != nil {
		panic(err)
	}
	suite, _ := strconv.ParseUint(os.Args[4], 16, 16)
	curve, _ := strconv.ParseUint(os.Args[5], 10, 16)
	cfg := &tls.Config{
		Certificates:     []tls.Certificate{cert},
		MinVersion:       tls.VersionTLS12,
		MaxVersion:       tls.VersionTLS12,
		CipherSuites:     []uint16{uint16(suite)},
		CurvePreferences: []tls.CurveID{tls.CurveID(curve)},
	}
	ln, err := tls.Listen("tcp", "127.0.0.1:0", cfg)
	if err != nil {
		panic(err)
	}
	os.WriteFile(os.Args[1], []byte(ln.Addr().String()), 0o644)
	c, err := ln.Accept()
	if err != nil {
		panic(err)
	}
	r := bufio.NewReader(c)
	for {
		line, err := r.ReadString('\n')
		if err != nil || line == "\r\n" {
			break
		}
	}
	body := "hello from go crypto/tls\n"
	fmt.Fprintf(c, "HTTP/1.1 200 OK\r\nContent-Length: %d\r\nConnection: close\r\n\r\n%s", len(body), body)
	c.(*tls.Conn).CloseWrite()
	buf := make([]byte, 64)
	c.Read(buf)
	c.Close()
}
