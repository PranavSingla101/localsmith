from dataclasses import dataclass


@dataclass(frozen=True)
class Line:
    name: str
    price: int
    quantity: int

    def subtotal(self) -> int:
        return self.price * self.quantity
