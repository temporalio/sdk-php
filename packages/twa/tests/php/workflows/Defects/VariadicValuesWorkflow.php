<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VariadicValuesWorkflow
{
    #[WorkflowMethod]
    public function run(int ...$values)
    {
        return [
            is_array($values),
            empty($values),
            is_int($values),
            $values === 1,
            (bool) $values,
            count($values),
            array_reduce($values, static fn(int $sum, int $value): int => $sum + $value, 0),
            in_array(1, $values, true),
        ];
    }
}
