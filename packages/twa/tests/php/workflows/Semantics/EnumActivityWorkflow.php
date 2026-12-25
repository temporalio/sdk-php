<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnumActivityWorkflow
{
    #[WorkflowMethod('EnumActivity')]
    public function run()
    {
        $size = yield Workflow::executeActivity('resize', [Size::Small], ActivityOptions::new()->withStartToCloseTimeout(5), Size::class);
        if ($size === Size::Large && !\is_string($size)) {
            yield Workflow::timer(1);
        }

        return $size;
    }
}
