<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RecursionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return $this->even(4);
    }

    private function even(int $count): bool
    {
        return $count === 0 || $this->odd($count - 1);
    }

    private function odd(int $count): bool
    {
        return $count !== 0 && $this->even($count - 1) && rand() > 0;
    }
}
