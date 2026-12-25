<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedArgumentInLoopWorkflow
{
    #[WorkflowMethod('ChangedArgumentInLoop')]
    public function run()
    {
        $queue = ['a', 'b', 'c'];
        $taken = [];
        while ($queue !== [] && \count($taken) < 5) {
            yield Workflow::timer(1);
            $taken[] = $this->upper(\array_shift($queue));
        }
        $attempt = 0;
        while (!$this->isLast(++$attempt)) {
            yield Workflow::timer(2);
        }

        return [$taken, $queue, $attempt];
    }

    private function upper(?string $text): string
    {
        return \strtoupper($text ?? 'none');
    }

    private function isLast(int $attempt): bool
    {
        return $attempt >= 3;
    }
}
