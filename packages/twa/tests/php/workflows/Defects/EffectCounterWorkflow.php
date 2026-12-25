<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EffectCounterWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::sideEffect(function () {
            $this->count++;

            return random_int(1, 9);
        });

        return $this->count;
    }
}
