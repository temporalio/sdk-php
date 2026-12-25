<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class Kid
{
    #[Workflow\WorkflowMethod('Kid')]
    public function run(): string
    {
        return 'kid';
    }
}
