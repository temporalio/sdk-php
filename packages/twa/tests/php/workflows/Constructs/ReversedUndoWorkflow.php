<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReversedUndoWorkflow
{
    #[WorkflowMethod('ReversedUndo')]
    public function run()
    {
        $hello = Workflow::newActivityStub(HelloActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $undo = [];
        foreach (['a' => 'hotel', 'b' => 'car', 'c' => 'plane'] as $key => $name) {
            $undo[$key] = static fn() => $hello->compose($name);
        }
        $last = array_pop($undo);
        yield $last();
        foreach (array_reverse($undo) as $step) {
            yield $step();
        }

        return [array_reverse(['a' => 1, 5 => 2, 'b' => 3, 9 => 4]), count($undo)];
    }
}
