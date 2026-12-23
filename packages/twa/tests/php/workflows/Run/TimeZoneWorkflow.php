<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimeZoneWorkflow
{
    private ?\DateTimeZone $zone = null;

    #[WorkflowMethod('TimeZone')]
    public function run()
    {
        $this->zone = new \DateTimeZone('UTC');

        return 'done';
    }
}
