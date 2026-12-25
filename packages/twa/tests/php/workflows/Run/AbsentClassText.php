<?php

declare(strict_types=1);

namespace App\Run;

final class AbsentClassText
{
    public static function of(\Throwable $failure): string
    {
        if ($failure instanceof \Vendor\Missing\ResponseException) {
            return (string) $failure->getResponse()->getStatusCode();
        }

        return 'failed';
    }

    public static function negated(\Throwable $failure): string
    {
        if (!($failure instanceof \Vendor\Missing\ResponseException)) {
            return 'failed';
        }

        return (string) $failure->getResponse()->getStatusCode();
    }
}
