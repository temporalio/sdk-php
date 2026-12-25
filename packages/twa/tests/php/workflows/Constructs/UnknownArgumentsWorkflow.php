<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownArgumentsWorkflow
{
    #[WorkflowMethod('UnknownArguments')]
    public function run()
    {
        $value = yield Workflow::sideEffect(static fn(): mixed => \hrtime(true));

        return [
            \abs($value),
            \max(1, $value),
            \min($value, 3),
            \in_array($value, [1, 2], true),
            \array_key_exists($value, [1 => 2]),
            \intdiv($value, 2),
            \strlen('' . $value),
        ];
    }
}
