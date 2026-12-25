<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PatternCallback
{
    #[WorkflowMethod]
    public function run()
    {
        return preg_replace_callback_array(['/a/' => 'trim', '/b/' => 'time'], 'ab');
    }
}
