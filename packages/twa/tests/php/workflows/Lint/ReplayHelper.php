<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayHelper
{
    #[WorkflowMethod]
    public function run()
    {
        if ($this->replaying()) {
            $this->send();
        }
    }

    private function replaying(): bool
    {
        return Workflow::isReplaying();
    }

    private function send(): void
    {
        Workflow::executeActivity('send', []);
    }
}
