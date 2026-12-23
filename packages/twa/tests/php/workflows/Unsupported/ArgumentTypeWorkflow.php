<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ArgumentTypeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return $this->double('5');
    }

    private function double(int $value): int
    {
        return $value * 2;
    }
}
