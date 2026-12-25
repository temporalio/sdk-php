<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LostMessageWorkflow
{
    private ?string $answer = null;
    private array $orders = [];

    #[WorkflowMethod]
    public function run()
    {
        $answer = yield from $this->ask();
        while (true) {
            $this->orders = [];
            yield Workflow::await(fn(): bool => $this->orders !== []);
            yield Workflow::timer(\count($this->orders));
            if ($answer === 'stop') {
                break;
            }
        }

        return $answer;
    }

    #[SignalMethod]
    public function answer(string $answer): void
    {
        $this->keep($answer);
    }

    #[SignalMethod]
    public function order(string $order): void
    {
        $this->orders[] = $order;
    }

    private function keep(string $answer): void
    {
        $this->answer = $answer;
    }

    private function ask(): \Generator
    {
        yield Workflow::timer(1);
        $this->answer = null;
        yield Workflow::awaitWithTimeout(5, fn(): bool => $this->isAnswered());

        return $this->answer;
    }

    private function isAnswered(): bool
    {
        return $this->answer !== null;
    }
}
