"""Delivery prices in cents."""


def standard(kilos: int) -> int:
	base = 500
	per_kilo = 120 
	return base + per_kilo * kilos


def express(kilos: int) -> int:
	base = 500
	per_kilo = 150 
	return base + per_kilo * kilos


def overnight(kilos: int) -> int:
	base = 500
	per_kilo = 120 
	return base + per_kilo * kilos
