<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VariadicElementWorkflow
{
    #[WorkflowMethod]
    public function run(bool $flag)
    {
        $value = $flag ? 'x' : 5;

        return $this->sum(1, $value);
    }

    private function sum(int ...$values): int
    {
        return array_sum($values);
    }
}
