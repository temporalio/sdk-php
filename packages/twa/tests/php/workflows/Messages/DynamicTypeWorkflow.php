<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicTypeWorkflow
{
    #[WorkflowMethod(dynamic: true)]
    public function run(ValuesInterface $args)
    {
        if ($args->count() > 1) {
            yield Workflow::timer($args->getValue(1, 'int'));
        }

        return $args->getValue(0, 'string');
    }
}
