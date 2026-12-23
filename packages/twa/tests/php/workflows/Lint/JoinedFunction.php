<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class JoinedFunction
{
    private const PREFIX = 'get';
    private const READ = self::PREFIX . 'env';

    #[WorkflowMethod]
    public function run()
    {
        return (self::READ)('HOME');
    }
}
