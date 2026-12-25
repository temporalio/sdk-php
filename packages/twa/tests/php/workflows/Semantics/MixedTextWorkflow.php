<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedTextWorkflow
{
    #[WorkflowMethod('MixedText')]
    public function run()
    {
        $value = yield Workflow::executeActivity('read', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        $text = 'value: ' . $value;
        if ($text === 'value: 1') {
            yield Workflow::timer(1);
        }

        return $text;
    }
}
