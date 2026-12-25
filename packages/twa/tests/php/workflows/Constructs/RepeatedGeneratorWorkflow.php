<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RepeatedGeneratorWorkflow
{
    #[WorkflowMethod('RepeatedGenerator')]
    public function run()
    {
        $results = [];
        foreach ([1, 2] as $number) {
            $results[] = yield from $this->step($number);
        }

        return $results;
    }

    private function step(int $number): \Generator
    {
        if ($number === 1) {
            $kept = 5;
        }
        yield Workflow::timer($number);

        return $kept ?? null;
    }
}
