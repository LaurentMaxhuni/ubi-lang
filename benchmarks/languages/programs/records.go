package main

import "fmt"

type Ball struct {
	x, y, vx, vy float64
	bounces      int32
}

func step(ball *Ball) Ball {
	x, y := ball.x+ball.vx, ball.y+ball.vy
	hitX, hitY := x < 0 || x > 100, y < 0 || y > 100
	next := Ball{x, y, ball.vx, ball.vy, ball.bounces}
	if hitX {
		next.vx = -ball.vx
	}
	if hitY {
		next.vy = -ball.vy
	}
	if hitX || hitY {
		next.bounces++
	}
	return next
}

func main() {
	var balls []Ball
	for n := 0; n < 1000; n++ {
		balls = append(balls, Ball{float64(n % 100), float64(n % 37),
			float64(n%7)*0.5 + 0.25, float64(n%5)*0.5 + 0.25, 0})
	}
	for i := 0; i < 5000; i++ {
		next := make([]Ball, 0, len(balls))
		for j := range balls {
			next = append(next, step(&balls[j]))
		}
		balls = next
	}
	total := int32(0)
	for _, ball := range balls {
		total += ball.bounces
	}
	fmt.Println(total)
}
