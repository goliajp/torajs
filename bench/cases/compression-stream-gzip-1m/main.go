// different: compress/gzip at level 6 is Go's own deflate implementation, not the one tr or bun runs; the compressed bytes differ, the printed trailer does not
package main

import (
	"bytes"
	"compress/gzip"
	"encoding/binary"
	"fmt"
	"os"
	"strconv"
	"strings"
)

func main() {
	n, _ := strconv.Atoi(os.Args[1])
	words := []byte(strings.Join(strings.Split(os.Args[2], ","), " ") + " ")
	input := make([]byte, n)
	seed := int64(1)
	for at := 0; at < n; {
		seed = (seed * 48271) % 2147483647
		w := int(seed % int64(len(words)))
		for k := w; k < len(words) && at < n; k++ {
			input[at] = words[k]
			at++
			if words[k] == ' ' {
				break
			}
		}
	}
	var out bytes.Buffer
	zw, _ := gzip.NewWriterLevel(&out, 6)
	for at := 0; at < n; at += 65536 {
		end := at + 65536
		if end > n {
			end = n
		}
		zw.Write(input[at:end])
	}
	zw.Close()
	gz := out.Bytes()
	tail := gz[len(gz)-8:]
	crc := binary.LittleEndian.Uint32(tail[0:4])
	size := binary.LittleEndian.Uint32(tail[4:8])
	fmt.Println(strconv.FormatUint(uint64(crc), 16), size, len(gz) < n)
}
