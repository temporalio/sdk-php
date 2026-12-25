<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DeclaredUnknownWorkflow
{
    #[WorkflowMethod('DeclaredUnknown')]
    public function run()
    {
        return $this->region() === 'eu' ? 'eu' : 'other';
    }

    private function region(): string
    {
        return \php_uname('n');
    }
}
