<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NextOfTheSameTypeWorkflow
{
    #[WorkflowMethod('NextOfTheSameType')]
    public function run()
    {
        $type = Workflow::getInfo()->type->name;
        yield Workflow::timer(1);

        return $type === 'NextOfTheSameType' ? yield Workflow::continueAsNew(Workflow::getInfo()->type->name) : $type;
    }
}
