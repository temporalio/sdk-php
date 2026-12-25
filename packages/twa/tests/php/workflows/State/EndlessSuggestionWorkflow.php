<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EndlessSuggestionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
        $rounds = 0;
        while (true) {
            yield Workflow::await(fn() => Workflow::allHandlersFinished());
            $rounds = Workflow::getInfo()->shouldContinueAsNew ? 1 : 0;
        }
    }
}
