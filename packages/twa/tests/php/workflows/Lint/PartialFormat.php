<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PartialFormat
{
    private const FMT = 'H:i';

    #[WorkflowMethod]
    public function run()
    {
        \DateTime::createFromFormat(self::FMT, '11:20');
        date_create_immutable_from_format('H:i', '11:20');
    }
}
