<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedConditionWorkflow
{
    #[WorkflowMethod('MixedCondition')]
    public function run(array $values)
    {
                yield Workflow::timer(1);
                $answers = [];
                while ($values !== []) {
                    $value = array_shift($values);
                    $answers[] = $value ? 'yes' : 'no';
                    $answers[] = !$value;
                }

                return $answers;
    }
}
