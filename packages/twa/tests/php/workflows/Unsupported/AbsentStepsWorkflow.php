<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Activities;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentStepsWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        yield $this->steps()->validate('A', 'ref', 1);
    }

    private function steps()
    {
        return AbsentBuilderOptions::make()->build(Activities::class);
    }
}
