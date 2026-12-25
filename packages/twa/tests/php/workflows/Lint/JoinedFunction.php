<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class JoinedFunction
{
    private const PREFIX = 'mk';
    private const READ = self::PREFIX . 'time';

    #[WorkflowMethod]
    public function run()
    {
        return (self::READ)(1);
    }
}
