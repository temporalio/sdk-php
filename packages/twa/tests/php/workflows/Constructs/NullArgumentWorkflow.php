<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullArgumentWorkflow
{
    #[WorkflowMethod('NullArgument')]
    public function run(?string $name)
    {
        try {
            $greeting = $this->greet(2, $name);
            yield Workflow::timer(1);
        } catch (\TypeError) {
            $greeting = 'nobody';
        }

        return $greeting;
    }

    private function greet(int $count, string $name): string
    {
        return "$count x $name";
    }
}
