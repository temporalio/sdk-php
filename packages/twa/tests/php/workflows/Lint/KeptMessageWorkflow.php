<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KeptMessageWorkflow
{
    private ?string $answer = null;
    private ?string $review = null;
    private bool $isOpen = false;
    private bool $isDone = false;
    private array $orders = [];

    #[WorkflowMethod]
    public function run()
    {
        foreach (['first', 'second'] as $question) {
            $this->answer = null;
            yield Workflow::timer(1);
            yield Workflow::await(fn(): bool => $this->answer !== null);
        }
        yield Workflow::timer(1);
        $this->review = null;
        $this->isOpen = true;
        yield Workflow::await(fn(): bool => $this->review !== null);
        do {
            yield Workflow::await(fn(): bool => $this->orders !== []);
            $orders = $this->orders;
            $this->orders = [];
            yield Workflow::timer(\count($orders));
        } while ($this->orders !== []);
        $this->orders = [];
        yield Workflow::await(fn(): bool => $this->orders !== []);

        while (!$this->isDone) {
            if (yield Workflow::awaitWithTimeout(60, fn(): bool => $this->isDone)) {
                break;
            }
            yield Workflow::timer(1);
            $this->isDone = true;
            yield Workflow::await(fn(): bool => $this->isDone);
        }

        return $this->answer;
    }

    #[SignalMethod]
    public function answer(string $answer): void
    {
        $this->answer = $answer;
    }

    #[SignalMethod]
    public function order(string $order): void
    {
        $this->orders[] = $order;
    }

    #[SignalMethod]
    public function end(): void
    {
        $this->isDone = true;
    }

    #[SignalMethod]
    public function review(string $review): void
    {
        if ($this->isOpen) {
            $this->review = $review;
        }
    }
}
