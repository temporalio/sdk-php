<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorInTryWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            return $this->pause();
        } catch (\Throwable) {
            return 'caught';
        }
    }

    private function pause(): \Generator
    {
        yield Workflow::timer(1);

        throw new \LogicException('later');
    }
}
