<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MissingTimestamp
{
    #[WorkflowMethod]
    public function run()
    {
        date('Y', null);
        gmdate('Y', null);
        idate('Y', null);
        getdate(null);
        localtime(associative: true);
        date_create('now');
        date_create_immutable('tomorrow');
    }
}
