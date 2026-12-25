<?php

declare(strict_types=1);

namespace App\Timers;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledTimerWorkflow
{
    private string $order = '';

    #[WorkflowMethod('CancelledTimer')]
    public function run()
    {
        $long = Workflow::async(function () {
            yield Workflow::timer(10);
            $this->order .= 'Long';
        });
        $short = Workflow::async(function () {
            yield Workflow::timer(5);
            $this->order .= 'Short';
        });
        yield Workflow::executeActivity('work', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        $this->order .= 'Work';
        $short->cancel();
        yield $long;

        return $this->order;
    }
}
