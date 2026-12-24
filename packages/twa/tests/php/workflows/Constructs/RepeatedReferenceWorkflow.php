<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RepeatedReferenceWorkflow
{
    private array $seen = [];

    private int $open = 0;

    #[WorkflowMethod('RepeatedReference')]
    public function run()
    {
        foreach ([1, 2] as $number) {
            $this->watch($number);
        }
        yield Workflow::await(fn(): bool => $this->open === 0);

        return $this->seen;
    }

    private function watch(int $number): void
    {
        $this->open++;
        $isDone = false;
        Workflow::async(function () use ($number, &$isDone): \Generator {
            yield Workflow::timer($number);
            $isDone = true;
        });
        Workflow::async(function () use ($number, &$isDone): \Generator {
            yield Workflow::await(static function () use (&$isDone): bool {
                return $isDone;
            });
            $this->seen[] = $number;
            $this->open--;
        });
    }
}
