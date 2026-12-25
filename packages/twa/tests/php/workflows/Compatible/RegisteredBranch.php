<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RegisteredBranch
{
    private bool $enabled = false;

    #[WorkflowMethod('Example')]
    public function run()
    {
        Workflow::registerSignal('enable', function (): void {
            $this->enabled = true;
        });
        yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        if ($this->enabled) {
            yield Workflow::executeActivity('beta', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
