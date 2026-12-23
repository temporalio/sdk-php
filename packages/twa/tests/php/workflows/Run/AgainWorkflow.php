<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AgainWorkflow
{
    private string $order = '';

    #[WorkflowMethod('Again')]
    public function run(string $when = 'now')
    {
        if ($when === 'now') {
            return yield Workflow::continueAsNew('Again', ['M']);
        }
        if ($when === 'timer') {
            yield Workflow::timer(1);
        } else {
            yield Workflow::await(fn() => $this->order !== '');
        }

        return yield Workflow::continueAsNew('Again', [$this->order]);
    }

    #[SignalMethod]
    public function go(bool $wait)
    {
        $this->order .= 'S';
        if ($wait) {
            yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');
            $this->order .= 'A';
        }
    }
}
