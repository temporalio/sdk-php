<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PatternCallbackWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return \preg_replace_callback_array(['/a/' => 'trim', '/b/' => 'App\change'], 'ab');
    }
}
