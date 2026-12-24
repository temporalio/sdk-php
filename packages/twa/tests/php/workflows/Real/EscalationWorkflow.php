<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EscalationWorkflow
{
    #[WorkflowMethod]
    public function run(Settings $settings)
    {
        if ($settings->escalation === null) {
            return;
        }

        yield Shop::activities()->report($settings->escalation->value);
    }
}
