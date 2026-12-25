<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EffectValueWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $value = yield Workflow::sideEffect(fn () => ['a' => 1]);

        return \is_array($value);
    }
}
