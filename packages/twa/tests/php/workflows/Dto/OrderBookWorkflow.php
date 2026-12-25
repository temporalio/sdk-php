<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OrderBookWorkflow
{
    private OrderBook $book;

    public function __construct()
    {
        $this->book = new OrderBook();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->book->orders !== []);
        $order = \array_shift($this->book->orders);

        return $this->price($order['units'], $order['name']);
    }

    #[SignalMethod]
    public function order(string $name, int $units): void
    {
        $this->book->orders[] = ['name' => $name, 'units' => $units];
    }

    private function price(int $units, string $name): string
    {
        return "$name:$units";
    }
}
