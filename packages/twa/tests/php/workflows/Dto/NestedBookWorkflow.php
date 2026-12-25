<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedBookWorkflow
{
    private OrderBook $book;

    public function __construct()
    {
        $this->book = new OrderBook();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => \count($this->book->orders) === 2);

        return \count($this->book->orders);
    }

    #[SignalMethod]
    public function keep(): void
    {
        $this->book->orders[] = ['before' => $this->book->orders];
    }
}
