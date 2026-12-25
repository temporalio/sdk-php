<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DateFormatWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [
            \DateTime::createFromFormat('Y', '2020'),
            \DateTimeImmutable::createFromFormat('Y-m-d', '2020-01-01'),
            date_create_from_format('Y', '2020'),
            \DateTime::createFromFormat('!Y', '2020'),
            \DateTimeImmutable::createFromFormat('Y|', '2020'),
            date_create_from_format('!Y', '2020'),
        ];
    }
}
