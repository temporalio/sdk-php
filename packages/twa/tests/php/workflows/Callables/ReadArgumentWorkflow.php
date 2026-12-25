<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReadArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return $this->apply('strlen');
    }

    private function apply(callable $change)
    {
        return \is_string($change) ? 0 : $change('abc');
    }
}
