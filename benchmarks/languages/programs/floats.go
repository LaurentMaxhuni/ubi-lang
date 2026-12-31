package main

import "fmt"

func main() {
	size := int32(1000)
	inside := int32(0)
	for row := int32(0); row < size; row++ {
		for column := int32(0); column < size; column++ {
			a := float64(column)*3.0/1000.0 - 2.0
			b := float64(row)*2.0/1000.0 - 1.0
			x, y := 0.0, 0.0
			steps := int32(0)
			for steps < 200 && x*x+y*y <= 4.0 {
				x, y = x*x-y*y+a, 2.0*x*y+b
				steps++
			}
			if steps == 200 {
				inside++
			}
		}
	}
	fmt.Println(inside)
}
